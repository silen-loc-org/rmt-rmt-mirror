open class G {
    protected var x: Int = 2
        protected get
    var y: Int = 3
        public get
    internal var z: Int = 4
        internal get
    var p: Int = 6
        private set
    fun touch(): Int = x + y + z + p
}

class GS : G() {
    fun peek(): Int = x
}

fun outG(g: G): Int = g.y + g.z

internal var tg: Int = 7
    internal get

fun readTg(): Int = tg

fun main() {
    val g = G()
    println(g.touch())
    println(GS().peek())
    println(outG(g))
    println(readTg())
}
