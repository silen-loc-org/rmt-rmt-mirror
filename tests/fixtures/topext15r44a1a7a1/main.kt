import kotlin.reflect.KProperty

// Top-level extension user delegates (row 15r44a1a7a1): a `val` on a `String` (non-null receiver, checked), a `val` on a
// nullable `String?`, a `val` and a `var` on a primitive `Int` (boxed as `thisRef`), and a `var` on a `String` with a
// `String` value. Read and written from `main` and from another function.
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

fun show() {
    println(2.count)
    5.count = 9
    println(5.count)
}

fun main() {
    println("a".tag)
    println(null.maybe)
    println(7.tagged)
    "a".label = "b"
    println("a".label)
    show()
}
