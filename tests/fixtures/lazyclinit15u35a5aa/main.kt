import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set $value")
    }
}

val lazyAny: Any? by lazy { 5 }

fun main() {
    var v by D()
    v = 3
    println(v)
    println(lazyAny)
}
