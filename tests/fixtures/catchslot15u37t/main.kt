// The slot of a catch parameter after a statement `try` whose type is not Unit (kotlinc keeps a temporary
// for its value), a body that returns, a body local ended before the catch, and a finally-only try.
class UnboundVar(val name: String) : RuntimeException("unbound $name")

class Num(val v: Int)

fun eval(n: Num, env: Map<String, Int>): Int = env[n.v.toString()] ?: throw UnboundVar("n")

fun statementTry(a: Int): Int {
    val x = a + 1
    val y = a + 2
    val env = mapOf("1" to x)
    try {
        eval(Num(y), env)
    } catch (ex: UnboundVar) {
        println(ex.message)
    }
    val tail = x + y
    return tail
}

fun laterLocal(a: Int): Int {
    val x = a + 1
    val env = mapOf("1" to x)
    try {
        eval(Num(a), env)
    } catch (ex: UnboundVar) {
        println(ex.message)
    }
    val k = x * 2
    println(k)
    return k
}

fun returnBody(a: Int): String {
    try {
        val left = a + 1
        return "ok $left"
    } catch (e: UnboundVar) {
        return "bad ${e.message}"
    }
}

fun valueTry(a: Int): Int {
    val r = try {
        val y = a + 2
        y * 3
    } catch (e: RuntimeException) {
        -1
    }
    val z = r + 1
    try {
        val w = z * 2
        println(w)
    } finally {
        println("f")
    }
    return z
}

fun finallyOnly(a: Int): Int {
    try {
        val w = a * 2
        println(w)
    } finally {
        println("f")
    }
    val q = a + 5
    try {
        val k = q
        println(k)
    } catch (e: IllegalStateException) {
        println(e.message)
    }
    return q
}

fun main() {
    println(statementTry(1))
    println(laterLocal(2))
    println(returnBody(3))
    println(valueTry(4))
    println(finallyOnly(5))
}
