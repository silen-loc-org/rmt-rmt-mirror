import kotlin.reflect.KProperty

// Delegated top-level extensions of one name (row 15r44a1a7a1a): a `val` on `String`, a `val` on `Int` and a `var` on
// `Long`, so the second and third delegate fields are `tag$delegate$1` and `tag$delegate$2`. Read and written from `main`
// and from another function.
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

val String.tag: String by Plain()
val Int.tag: String by Plain()
var Long.tag: Int by Counter()

fun show() {
    println(8L.tag)
    8L.tag = 20
    println(8L.tag)
}

fun main() {
    println("a".tag)
    println(7.tag)
    show()
}
