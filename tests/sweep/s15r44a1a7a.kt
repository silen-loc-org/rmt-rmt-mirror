import kotlin.reflect.KProperty

// Top-level user delegates (row 15r44a1a7a): `val` and `var` with `getValue`/`setValue` of a class, a delegate with a
// constructor argument, two delegated properties of one file, a private one, reads from `main` and from another function.
class Plain {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): String = "plain:" + p.name
}

class Named(val prefix: String) {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): String = prefix + p.name
}

class Counter {
    var n = 0
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = n++
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        n = v
    }
}

val top: String by Plain()
var count: Int by Counter()
val labelled: String by Named("n-")
val other: String by Plain()
private val hidden: String by Named("h-")
private var secret: Int by Counter()

fun main() {
    println(top)
    println(count)
    count = 5
    println(count)
    println(labelled)
    println(other)
    println(hidden)
    secret = 7
    println(secret)
    show()
}

fun show() {
    println(count)
    println(top + other)
    println(labelled)
    count += 3
    println(count)
}
