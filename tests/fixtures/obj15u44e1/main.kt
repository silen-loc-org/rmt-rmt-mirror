interface X { fun f(): Int }

fun make(g: () -> X): X = g()

fun g(): X {
    run { println(0) }
    return make { object : X { override fun f() = 1 } }
}

fun h(): Int {
    val q = run { object : X { override fun f() = 2 } }
    val r = make { object : X { override fun f() = 3 } }
    return q.f() + r.f()
}

fun k(): X = make { object : X { override fun f() = 4 } }

fun nested(): Int {
    val a = make { make { object : X { override fun f() = 5 } } }
    return a.f()
}

fun twoInOne(): Int {
    val u = make {
        val p = object : X { override fun f() = 1 }
        val q = object : X { override fun f() = 2 }
        object : X { override fun f() = p.f() + q.f() }
    }
    return u.f()
}

fun members(): Int {
    val a = make {
        object : X {
            override fun f(): Int {
                val h = make { object : X { override fun f() = 9 } }
                return h.f()
            }
        }
    }
    return a.f()
}

fun inner(): Int {
    val a = make {
        val inner = make { object : X { override fun f() = 7 } }
        object : X { override fun f() = inner.f() + 1 }
    }
    return a.f()
}

val plain: X = make { object : X { override fun f() = 8 } }
val lam: X = make { object : X { override fun f() = 6 } }

class Holder {
    val inst: X = make { object : X { override fun f() = 6 } }
}

fun main() {
    println(g().f() + h() + k().f() + nested() + twoInOne() + members() + inner())
    println(plain.f() + lam.f() + Holder().inst.f())
}
