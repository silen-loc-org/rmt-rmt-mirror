import kotlin.properties.Delegates

class Outer {
    companion object {
        @JvmStatic
        val d by lazy { 3 }
        @JvmStatic
        var o by Delegates.observable(1) { _, _, _ -> }
        fun get(): Int = d + o
        fun bump(): Int {
            o = o + 2
            return d + o
        }
    }
}

fun main() {
    println(Outer.d)
    println(Outer.o)
    Outer.o = 7
    println(Outer.o)
    println(Outer.get())
    println(Outer.bump())
}
