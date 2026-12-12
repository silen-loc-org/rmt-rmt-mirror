sealed class O<out T> {
    class S<out T>(val value: T) : O<T>()
    class F(val msg: String) : O<Nothing>()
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
    return when (n) {
        is N.A -> n
        is N.B -> n
    }
}

fun <T> pickUse(o: O<T>): String {
    return when (o) {
        is O.S -> o.value.toString()
        is O.F -> o.msg
    }
}

fun main() {
    println(pickNoVal(O.S(2)) is O.S<*>)
    println(pickNon(N.A(3)) is N.A)
    println(pickUse(O.F("x")))
}
