import kotlin.reflect.KProperty

class D {
    var store = 1
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = store + property.name.length
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        store = value
    }
}

class K(val m: Map<String, Int>) {
    fun f(): Int {
        val a by lazy { 5 }
        val n by D()
        var w by D()
        w = 4
        return n + a + w
    }

    fun g(): Int {
        val mp by m
        val k: Int by m
        return k + mp
    }

    fun h(): Int {
        val q by D()
        return q
    }
}

fun main() {
    println(K(mapOf("k" to 3, "mp" to 2)).f())
    println(K(mapOf("k" to 3, "mp" to 2)).g())
    println(K(mapOf()).h())
}
