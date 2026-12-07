using System;

namespace Tixel
{
    public interface ICommand
    {
        internal IntPtr CreateOp(Geometry geometry);
    }
}
