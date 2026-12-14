using System;

namespace Tixel
{
    public sealed class Modulation : ICommand
    {
        private readonly ModulationBank _bank;
        private readonly SamplingConfig _samplingConfig;
        private readonly ModulationBuffer _buffer;
        private readonly LoopBehavior _loopBehavior;
        private readonly TransitionMode _transitionMode;

        public Modulation(SamplingConfig config, ModulationBuffer data, LoopBehavior loopBehavior = default, TransitionMode transitionMode = default)
            : this(ModulationBank.B0, config, data, loopBehavior, transitionMode)
        {
        }

        public Modulation(ModulationBank bank, SamplingConfig config, ModulationBuffer data, LoopBehavior loopBehavior = default, TransitionMode transitionMode = default)
        {
            _bank = bank;
            _samplingConfig = config;
            _buffer = data;
            _loopBehavior = loopBehavior;
            _transitionMode = transitionMode;
        }

        public static ModulationBuffer ModulationBuffer() => new ModulationBuffer();

        public static uint? SamplesPerPeriod(ushort divider, Freq freq) =>
            NativeModulation.tixel_modulation_samples_per_period(divider, freq.Hz, out var value) ? value : null;

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativeModulationOp.tixel_op_modulation(
                (byte)_bank, _samplingConfig.Divide(), _buffer.Handle, _loopBehavior.Wire, (byte)_transitionMode);

        public static void Sine(Freq freq, SineOption option, SamplingConfig config, ModulationBuffer dst)
        {
            var sampling = config.Divide();
            NativeAbi.Check((err, len) => NativeModulation.tixel_modulation_sine(freq.Hz, option.ToNative(), sampling, dst.Handle, err, len));
        }

        public static void Square(Freq freq, SquareOption option, SamplingConfig config, ModulationBuffer dst)
        {
            var sampling = config.Divide();
            NativeAbi.Check((err, len) => NativeModulation.tixel_modulation_square(freq.Hz, option.ToNative(), sampling, dst.Handle, err, len));
        }

        public static void Constant(byte amplitude, ModulationBuffer dst)
        {
            if (NativeModulation.tixel_modulation_constant(amplitude, dst.Handle) != 0)
            {
                throw new TixelException("constant modulation failed");
            }
        }

        public static void Fourier(SineComponent[] components, FourierOption option, SamplingConfig config, ModulationBuffer dst)
        {
            var sampling = config.Divide();
            var native = new SineComponentNative[components.Length];
            for (var i = 0; i < components.Length; i++)
            {
                var c = components[i];
                native[i] = new SineComponentNative
                {
                    Freq = c.Freq.Hz,
                    Option = c.Option.ToNative(),
                };
            }
            NativeAbi.Check((err, len) => NativeModulation.tixel_modulation_fourier(native, (UIntPtr)components.Length, option.ToNative(), sampling, dst.Handle, err, len));
        }

        public static void RadiationPressure(ModulationBuffer buffer)
        {
            if (NativeModulation.tixel_modulation_radiation_pressure(buffer.Handle) != 0)
            {
                throw new TixelException("radiation pressure failed");
            }
        }
    }
}
