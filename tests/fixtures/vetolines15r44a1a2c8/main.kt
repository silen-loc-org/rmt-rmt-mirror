import kotlin.properties.Delegates

class Holder {
    companion object {
        var s: String by Delegates.vetoable("a") { p, o, n -> println("${p.name} $o->$n"); n.length < 5 }

        fun bump(): String {
            s = s + "x"
            return s
        }
    }
}

class Plain {
    var t: String by Delegates.vetoable("a") { p, o, n -> println("${p.name} $o->$n"); n.length < 5 }
}

class Constant {
    var c: String by Delegates.vetoable("a") { p, o, n -> println("x"); true }
}

class Equal {
    var e: String by Delegates.vetoable("a") { p, o, n -> println("x"); n == "a" }
}

class Local {
    var l: String by Delegates.vetoable("a") { p, o, n -> val q = n.length; q < 5 }
}

class Lines {
    var m: String by Delegates.vetoable("a") { p, o, n ->
        println("x")
        n.length < 5
    }
}

object Obj {
    var u: String by Delegates.vetoable("a") { p, o, n -> println("${p.name} $o->$n"); n.length < 5 }
}

var topS: String by Delegates.vetoable("a") { p, o, n -> println("${p.name} $o->$n"); n.length < 5 }

fun main() {
    println(Holder.bump())
    Holder.s = "bb"
    Holder.s = "too long"
    println("${Holder.s}")
    val pl = Plain()
    pl.t = "xy"
    pl.t = "too long"
    Constant().c = "a"
    Equal().e = "a"
    Local().l = "abc"
    Lines().m = "abc"
    Obj.u = "q"
    topS = "zz"
    println(topS)
}
