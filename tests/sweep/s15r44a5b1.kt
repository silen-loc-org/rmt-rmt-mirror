// Row 15r44a5b1: `@JvmStatic` on delegated companion properties (`by lazy`, `Delegates.observable`, a user class
// delegate, a nullable `String` observable). Each access goes through the outer class's forwarders.
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Counter {
    var n = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = n
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) { n = value }
}

class Outer {
    companion object {
        @JvmStatic
        val d by lazy { 3 }
        @JvmStatic
        var o by Delegates.observable(1) { _, _, _ -> }
        @JvmStatic
        var c: Int by Counter()
        @JvmStatic
        var s: String by Delegates.observable("a") { _, _, _ -> }
        @JvmStatic
        var nul: String? by Delegates.observable(null) { _, _, _ -> }
        @JvmStatic
        val big: Long by lazy { 9L }

        fun get(): Int = d + o
        fun bump(): Int {
            o = o + 2
            c += 1
            return d + o + c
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
    Outer.c = 4
    println(Outer.c)
    Outer.s = "b"
    println(Outer.s)
    println(Outer.big)
    Outer.nul = "x"
    println(Outer.nul)
}
