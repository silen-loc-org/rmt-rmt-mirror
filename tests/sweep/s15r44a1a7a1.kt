import kotlin.reflect.KProperty

// Top-level extension user delegates (row 15r44a1a7a1): a `val` and a `var` on `String` and on `String?`, a `val` and a
// `var` on a primitive `Int`, read and written from `main` and from another function, with a delegate that holds state.
class Plain {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): String = "plain:" + p.name
}

class Counter {
    var k = 1
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = k++
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        k = v
    }
}

class Hold {
    var v = "h"
    operator fun getValue(thisRef: Any?, p: KProperty<*>): String = v + p.name
    operator fun setValue(thisRef: Any?, p: KProperty<*>, x: String) {
        v = x
    }
}

val String.tag: String by Plain()
val String?.maybe: String by Plain()
val Int.tagged: String by Plain()
var Int.count: Int by Counter()
var String.label: String by Hold()

fun bump() {
    3.count = 4
    println(3.count)
    "q".label = "r"
}

fun main() {
    println("a".tag)
    println(null.maybe)
    println(7.tagged)
    "a".label = "b"
    println("a".label)
    println(2.count)
    bump()
    println("z".label)
}
