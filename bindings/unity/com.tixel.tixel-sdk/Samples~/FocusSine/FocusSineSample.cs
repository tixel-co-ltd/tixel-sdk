using System.Collections.Generic;
using UnityEngine;
using Tixel;
using static Tixel.Units;

namespace Tixel.Samples
{
    public sealed class FocusSineSample : MonoBehaviour
    {
        private Client _client;
        private Geometry _geometry;

        private async void Start()
        {
            _geometry = new Geometry(new List<TixelDevice> { new TixelDevice(Vector3.zero) });
            _client = await Client.OpenAsync(_geometry, new TransportOption { Iface = Interface.Loopback() });
            await _client.SendAsync(new Clear());

            var target = _geometry.Center + new Vector3(0f, 0f, -0.15f);
            var wavelength = Pattern.Wavelength(340 * m / s);
            using var phases = _geometry.PhaseBuffer();
            using var intensities = _geometry.IntensityBuffer();
            Pattern.Focus(_geometry, target, wavelength, phases);

            using var modulation = Modulation.ModulationBuffer();
            var samplingConfig = SamplingConfig.Freq4k;
            Modulation.Sine(200 * Hz, new SineOption(), samplingConfig, modulation);

            await _client.SendAsync(new Pattern(phases, intensities));
            await _client.SendAsync(new Modulation(samplingConfig, modulation));

            Debug.Log($"Tixel: emitting a 200 Hz AM focus at {target} (Unity frame, metres)");
        }

        private async void OnDestroy()
        {
            if (_client != null)
            {
                try
                {
                    using var phases = _geometry.PhaseBuffer();
                    using var silent = _geometry.IntensityBuffer();
                    silent.CopyFrom(new byte[_geometry.NumTransducers]);
                    await _client.SendAsync(new Pattern(phases, silent));
                }
                finally
                {
                    _client.Dispose();
                    _client = null;
                }
            }
            _geometry?.Dispose();
            _geometry = null;
        }
    }
}
