import kotlin.reflect.KProperty

// A delegated top-level property that is not an extension and a delegated extension of the same name (row 15r44a1a7a1a):
// `tag$delegate` is the plain property's field, `tag$delegate$1` the extension's. A `var` extension on `Int` too.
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
val String.tag: String by Plain()
var Int.tag: Int by Counter()

fun main() {
    println(tag)
    println("a".tag)
    3.tag = 9
    println(3.tag)
}
