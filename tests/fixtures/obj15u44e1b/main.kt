interface X { fun f(): Int }

class Impl : X { override fun f(): Int = 9 }

val tvar: X = object : X { override fun f(): Int = 1 }
var tvar2: X = object : X { override fun f(): Int = 2 }
private val tpriv: X = object : X { override fun f(): Int = 3 }
val tany: Any = object : X { override fun f(): Int = 4 }
val tsub: X = Impl()
val tnull: X? = object : X { override fun f(): Int = 5 }
val tfun: () -> Int = { 6 }
val tanon = object : X { override fun f(): Int = 7 }

class H {
    val prop: X = object : X { override fun f(): Int = 2 }
}

fun ret(): X = object : X { override fun f(): Int = 3 }

fun g(x: X): Int = x.f()

object O {
    val inobj: X = object : X { override fun f(): Int = 8 }
}

fun main() {
    val x: X = object : X { override fun f(): Int = 4 }
    println(x.f())
    println(g(object : X { override fun f(): Int = 5 }))
    val p = object : X { override fun f(): Int = 6 }
    println(p.f())
    println(tvar.f() + tvar2.f() + tpriv.f() + (tany as X).f() + tsub.f() + tnull!!.f() + tfun() + tanon.f())
    println(O.inobj.f() + 0 + H().prop.f() + ret().f())
}
