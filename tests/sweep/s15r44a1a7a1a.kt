import kotlin.reflect.KProperty

// Delegated top-level extensions of one name (row 15r44a1a7a1a): three `tag` extensions (`String?`, `Int`, `Long` with a
// `var`) and a non-extension `tag` among them, read and written from `main` and another function. Runs on the JVM.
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

val tag: String by Plain()
val String?.tag: String by Plain()
val Int.tag: String by Plain()
var Long.tag: Int by Counter()

fun show() {
    println(8L.tag)
    8L.tag = 20
    println(8L.tag)
}

fun main() {
    println(tag)
    println(null.tag)
    println(7.tag)
    show()
}
