// Row 15u41i5e: a smart-cast value used where its declared supertype is expected needs no checkcast.
sealed class N {
    class A(val x: Int) : N() {
        fun ax(): Int = x + 1
    }
    class B(val y: String) : N()
}

fun pickOne(n: N): N {
    if (n is N.A) return n
    return N.B("x")
}

fun pickExpr(n: N): N = if (n is N.A) n else N.B("d")

fun take(x: N): String = if (x is N.A) "a" else "b"

fun useArg(n: N): String {
    if (n is N.A) return take(n)
    return "none"
}

fun pickLocal(n: N): N {
    if (n is N.A) {
        val x: N = n
        return x
    }
    return N.B("y")
}

fun pickElvis(n: N?): N {
    if (n is N.A) return n ?: N.B("e")
    return n ?: N.B("f")
}

fun useSub(n: N): Int {
    if (n is N.A) return n.ax()
    return 0
}

fun main() {
    println(pickOne(N.A(4)) is N.A)
    println(pickExpr(N.A(1)) is N.A)
    println(useArg(N.A(2)))
    println(pickLocal(N.A(3)) is N.A)
    println(pickElvis(N.A(5)) is N.A)
    println(useSub(N.A(6)))
}
