// Row 15r44a1a2b1: `Delegates.observable` and `vetoable` of a `Byte`, `Short` and `Any` in a class, an object, a
// companion and at top level, read and written at run time (the values are read back with arithmetic and `is`).
import kotlin.properties.Delegates

class Meter {
    var level: Byte by Delegates.observable(1) { p, old, new -> println("${p.name} $old->$new") }
    var gain: Short by Delegates.vetoable(2) { _, old, new -> new >= old }
    var tag: Any by Delegates.observable("x") { _, old, new -> println("tag $old $new") }
    var extra: Any? by Delegates.vetoable(null) { _, _, new -> new != null }
    fun total(): Int = level + gain
    fun describe(): String = if (tag is String) "str ${tag}" else "other $tag"
}

object Dial {
    var position: Byte by Delegates.observable(3) { _, old, new -> println("pos $old $new") }
    var value: Any by Delegates.vetoable(4) { _, _, new -> new is Int }
}

class Registry {
    companion object {
        var code: Short by Delegates.observable(5) { _, old, new -> println("code $old $new") }
        var item: Any by Delegates.observable(6) { _, _, _ -> println("item") }
        fun bump() {
            code = (code + 1).toShort()
            item = "b"
        }
    }
}

var topLevel: Byte by Delegates.observable(7) { _, old, new -> println("top $old $new") }
var topAny: Any by Delegates.vetoable("t") { _, _, new -> new is String }

fun main() {
    val m = Meter()
    m.level = 9
    m.level = 10
    m.gain = 11
    m.gain = 1
    m.gain = 0
    m.tag = "y"
    m.tag = 12
    m.extra = "z"
    m.extra = null
    println("${m.total()} ${m.describe()} ${m.extra}")
    Dial.position = 8
    Dial.value = 3
    Dial.value = "no"
    println("${Dial.position} ${Dial.value}")
    Registry.bump()
    Registry.code = 2
    println("${Registry.code} ${Registry.item}")
    topLevel = 4
    topAny = "u"
    topAny = 1
    println("$topLevel $topAny")
}
