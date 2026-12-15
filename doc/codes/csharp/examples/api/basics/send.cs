using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiBasicsSend;

internal static class Sample
{
    internal static async Task Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice(), new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var wavelength = Pattern.Wavelength(340.0f * m / s);

        var leftTarget = geometry.Center + Offset(-40.0f * mm, 0.0f * mm, 150.0f * mm);
        using var intensities = geometry.IntensityBuffer();
        using var left = geometry.PhaseBuffer();
        Pattern.Focus(geometry, leftTarget, wavelength, left);

        var rightTarget = geometry.Center + Offset(40.0f * mm, 0.0f * mm, 150.0f * mm);
        using var right = geometry.PhaseBuffer();
        Pattern.Focus(geometry, rightTarget, wavelength, right);

        using var modulation = Modulation.ModulationBuffer();
        Modulation.Sine(150 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);

        // ANCHOR: api
        await client.SendAsync(new SetSilencer());

        await client.SendAsync(new Pattern(left, intensities));

        await client.SendAsync(new ICommand[]
        {
            new SetSilencer(),
            new Pattern(left, intensities),
            new Modulation(SamplingConfig.Freq4k, modulation),
        });
        // ANCHOR_END: api

        // ANCHOR: streaming
        var patternReply = await client.SubmitAsync(new Pattern(left, intensities));
        var modulationReply = await client.SubmitAsync(new Modulation(SamplingConfig.Freq4k, modulation));
        await patternReply;
        await modulationReply;
        // ANCHOR_END: streaming

        // ANCHOR: each
        await client.SendAsync(Command.Each(device =>
            device.Idx % 2 == 0 ? new Pattern(left, intensities) : new Pattern(right, intensities)));
        // ANCHOR_END: each

        // ANCHOR: each_boxed
        await client.SendAsync(Command.Each(device =>
            device.Idx % 2 == 0 ? new Pattern(left, intensities) : new SetSilencer()));
        // ANCHOR_END: each_boxed
    }
}
