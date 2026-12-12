// `Delegates.observable` and `vetoable` of a `Byte`, `Short` and `Any` (`Any?`) in a class, an object, a companion
// and at top level. Row 15r44a1a2b1.
import kotlin.properties.Delegates

class Small {
    var b: Byte by Delegates.observable(1) { p, old, new -> println("${p.name} $old->$new") }
    var s: Short by Delegates.vetoable(2) { _, _, new -> new > 0 }
    var a: Any by Delegates.observable("x") { _, old, new -> println("a $old $new") }
    var n: Any? by Delegates.vetoable(null) { _, _, new -> new != null }
}

object Config {
    var level: Byte by Delegates.observable(3) { _, old, new -> println("level $old $new") }
    var any: Any by Delegates.vetoable(4) { _, _, new -> new != null }
}

class Holder {
    companion object {
        var k: Short by Delegates.observable(5) { _, old, new -> println("k $old $new") }
        var m: Any by Delegates.observable(6) { _, _, _ -> println("m") }
    }
}

var top: Byte by Delegates.observable(7) { _, old, new -> println("top $old $new") }
var topAny: Any by Delegates.vetoable("t") { _, _, new -> new is String }

fun main() {
    val s = Small()
    s.b = 9
    s.b = 10
    s.s = 11
    s.s = -1
    s.a = "y"
    s.a = 12
    s.n = "z"
    s.n = null
    println("${s.b} ${s.s} ${s.a} ${s.n}")
    Config.level = 8
    Config.any = 3.5
    println("${Config.level} ${Config.any}")
    Holder.k = 2
    Holder.m = "q"
    println("${Holder.k} ${Holder.m}")
    top = 4
    topAny = "u"
    topAny = 1
    println("$top $topAny")
}
