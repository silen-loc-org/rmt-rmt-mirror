import kotlin.reflect.KProperty

// A top-level `by lazy` and a plain top-level value beside a local user delegate: the file's static initializer
// builds `$$delegatedProperties` and has no line table (row 15u35a5aa).
class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set $value")
    }
}

val lazyAny: Any? by lazy { 5 }
val plain = 6

fun main() {
    var v by D()
    v = 3
    println(v)
    println(lazyAny)
    println(plain)
}
