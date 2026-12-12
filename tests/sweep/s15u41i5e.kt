// Row 15u41i5e: a smart-cast value used where its declared supertype is expected (return, expression body, local
// initializer, elvis) needs no checkcast back. Run-time check: each shape prints a value read through the supertype.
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

fun label(n: N): String = when (val v = pickOne(n)) {
    is N.A -> "A" + v.x
    is N.B -> "B" + v.y
}

fun main() {
    println(label(pickOne(N.A(4))))
    println(label(pickOne(N.B("q"))))
    println(label(pickExpr(N.A(1))))
    println(label(pickLocal(N.A(3))))
    println(label(pickElvis(N.A(5))))
    println(label(pickElvis(null)))
    println(useSub(N.A(6)))
    println(useSub(N.B("z")))
}
