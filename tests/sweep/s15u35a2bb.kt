import kotlin.reflect.KProperty

class D {
    var store = 1
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = "d" + store + property.name
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: String) {
        store = value.length
    }
}

class K(val m: Map<String, Int>) {
    val lz by lazy { "l" }

    fun f(): String {
        val a by lazy { "a" }
        val n by D()
        return a + n
    }

    val p by D()

    fun g(): String {
        val s by D()
        val t by lazy { "t" }
        var w by D()
        w = "xyz"
        return s + t + w
    }

    fun h(): Int {
        val mp by m
        return mp
    }

    var q by D()
}

fun main() {
    val k = K(mapOf("mp" to 7))
    println(k.lz)
    println(k.p)
    println(k.f())
    println(k.g())
    println(k.h())
    println(k.q)
    k.q = "four"
    println(k.q)
}
