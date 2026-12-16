import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 10 + property.name.length
}

fun top(): Int {
    val t by D()
    return t
}

class K {
    fun f(): Int {
        val n by D()
        val s by lazy { 3 }
        return n + s
    }
}

class J {
    fun g(): Int {
        val r by D()
        return r
    }
}

fun main() {
    println(top())
    println(K().f())
    println(J().g())
}
