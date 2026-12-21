// Explicit getters that are the property's visibility (`protected get`, `public get`, `internal get`) are default
// getters on their own lines; an internal one is mangled (`getZ$main`), read from a subclass and from `main`.
open class Gauge {
    protected var level: Int = 2
        protected get

    var reading: Int = 3
        public get

    internal var inner: Int = 4
        internal get

    fun total(): Int = level + reading + inner

    fun bump() {
        level = level + 1
    }
}

class Dial : Gauge() {
    fun show(): Int = level * 10
}

internal var scale: Int = 5
    internal get

fun main() {
    val g = Gauge()
    g.bump()
    println(g.total())
    println(Dial().show())
    println(g.reading + g.inner)
    println(scale)
}
