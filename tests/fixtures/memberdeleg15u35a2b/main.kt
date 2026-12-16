import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 7
}

class K {
    fun f(): Int {
        val n by D()
        return n
    }
}

fun main() {
    println(K().f())
}
