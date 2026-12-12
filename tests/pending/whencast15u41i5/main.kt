sealed class O<out T> {
    class S<out T>(val value: T) : O<T>()
    class F(val msg: String) : O<Nothing>()
}

fun <T> pick(o: O<T>, b: Boolean): O<T> {
    return when (val first = o) {
        is O.S -> first
        is O.F -> first
    }
}

fun <T> pickUse(o: O<T>): String {
    return when (val first = o) {
        is O.S -> first.value.toString()
        is O.F -> first.msg
    }
}

fun <T> pickNoVal(o: O<T>): O<T> {
    return when (o) {
        is O.S -> o
        is O.F -> o
    }
}

sealed class N {
    class A(val x: Int) : N()
    class B(val y: String) : N()
}

fun pickNon(n: N): N {
    return when (val first = n) {
        is N.A -> first
        is N.B -> first
    }
}

fun main() {
    println(pick(O.S(1), true) is O.S<*>)
    println(pickUse(O.F("x")))
    println(pickNoVal(O.S(2)) is O.S<*>)
    println(pickNon(N.A(3)) is N.A)
}
