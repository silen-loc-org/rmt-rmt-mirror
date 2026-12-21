import kotlin.reflect.KProperty

// Top-level user delegates whose `by` is a top-level property (row 15r44a1a7a2): a plain property (read through its own
// field), a private one, a generic `getValue`, and a property with a custom getter (its value is stored in the
// delegate's own field, as kotlinc does).
class Store {
    var stored: Int = 0
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = stored
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        stored = v
    }
}

class Plain {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): String = "v:" + p.name
}

class Box<T>(var value: T) {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): T = value
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: T) {
        value = v
    }
}

val st = Store()
var top: Int by st
val pl = Plain()
val tag: String by pl
private val pst = Store()
private var secret: Int by pst
val bx = Box(3)
var boxed: Int by bx

var calls = 0
val alt: Store
    get() {
        calls++
        return Store()
    }
var viaGetter: Int by alt

fun bump(): Int {
    secret = secret + 1
    return secret
}

fun main() {
    println(top)
    top = 5
    println(top)
    println(st.stored)
    println(tag)
    println(bump())
    println(bump())
    boxed = 4
    println(boxed)
    println(bx.value)
    println(viaGetter)
    viaGetter = 2
    println(viaGetter)
    println(calls)
}
