using Xunit;

namespace Tixel.Tests
{
    public class TracingTests
    {
        [Fact]
        public void TracingIsInitializedOncePerProcess()
        {
            Assert.Equal("info", new TracingOption().DefaultFilter);
            Assert.Equal(LogWriter.Stdout, default(TracingOption).Writer);
            Assert.Equal(LogWriter.Stderr, new TracingOption { Writer = LogWriter.Stderr }.Writer);

            var option = new TracingOption { DefaultFilter = "off", Writer = LogWriter.Stderr };
            using var guard = Tracing.Init(option);
            var e = Assert.Throws<TixelException>(() => Tracing.Init(option));
            Assert.Contains("tracing subscriber", e.Message);
            Assert.Throws<TixelException>(() => Tracing.Init(new TracingOption { DefaultFilter = "a\0b" }));
        }
    }
}
