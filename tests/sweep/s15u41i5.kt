// Row 15u41i5: a `when` branch that is a smart cast to a subtype, read as the `when`'s declared supertype, needs no checkcast.
sealed class O<out T> {
    class S<out T>(val value: T) : O<T>()
    class F(val msg: String) : O<Nothing>()
}

fun <T> pick(o: O<T>, b: Boolean): O<T> {
    return when (o) {
        is O.S -> o
        is O.F -> o
    }
}

fun <T> pickVal(o: O<T>): O<T> {
    return when (val first = o) {
        is O.S -> first
        is O.F -> first
    }
}

fun <T> pickUse(o: O<T>): String {
    return when (o) {
        is O.S -> o.value.toString()
        is O.F -> o.msg
    }
}

sealed class N {
    class A(val x: Int) : N()
    class B(val y: String) : N()
}

fun pickNon(n: N): N = when (n) {
    is N.A -> n
    is N.B -> n
}

fun pickOne(n: N): N {
    if (n is N.A) return n
    return N.B("x")
}

fun main() {
    println(pick(O.S(1), true) is O.S<*>)
    println(pickVal(O.F("v")) is O.F)
    println(pickUse(O.S(7)))
    println(pickNon(N.A(3)) is N.A)
    println(pickOne(N.A(4)) is N.A)
}
