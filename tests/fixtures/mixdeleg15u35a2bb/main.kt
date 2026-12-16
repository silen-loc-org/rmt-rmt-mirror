import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = "d:" + property.name
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: String) {}
}

class K {
    fun f(): String {
        val n by D()
        return n
    }
    val p by D()
    fun g(): String {
        val m by D()
        var w by D()
        w = "x"
        return m + w
    }
    var q by D()
}

fun main() {
    val k = K()
    println(k.p)
    println(k.f())
    println(k.g())
    println(k.q)
}
