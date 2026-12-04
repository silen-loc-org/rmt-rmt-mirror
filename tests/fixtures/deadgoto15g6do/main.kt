package p

sealed class R
class A(val d: String) : R()
class B(val d: String) : R()

class M(val n: Int, val d: String)

fun route(ok: Boolean, r: R): M = when {
    ok -> when (r) {
        is A -> M(0, r.d)
        is B -> M(1, r.d)
    }
    else -> M(2, "none")
}

fun pick(a: Int, r: R): String = if (a > 0) {
    when (r) {
        is A -> r.d
        is B -> r.d + "!"
    }
} else "z"
