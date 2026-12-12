sealed class O<out T> {
    class S<out T>(val value: T) : O<T>()
    class F(val msg: String) : O<Nothing>()
}

enum class E { A, B }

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

fun one(o: O<Int>): Int = when (val first = o) { is O.S -> 1; else -> 2 }
fun constInt(i: Int): Int = when (val x = i) { 1 -> 10; 2 -> 20; else -> x }
fun constUnused(i: Int): Int = when (val x = i) { 1 -> 10; else -> 0 }
fun enumSub(e: E): Int = when (val x = e) { E.A -> 1; E.B -> 2 }
fun expr(i: Int): Int = when (val x = i + 1) { 1 -> 10; else -> x }
fun two(o: O<Int>): Int = when (val first = o) { is O.S -> 1; is O.F -> 2; else -> 3 }

fun main() {
    println(pick(O.S(1), true) is O.S<*>)
    println(pickUse(O.F("x")))
    println(pickNoVal(O.S(2)) is O.S<*>)
    println(pickNon(N.A(3)) is N.A)
    println(one(O.S(1)) + constInt(2) + constUnused(1) + enumSub(E.A) + expr(3) + two(O.F("")))
}
