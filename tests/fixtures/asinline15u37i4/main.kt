class Logout(val user: String)

inline fun <reified E : Any> asE(x: Any): E = x as E

inline fun <reified E : Any> asNullable(x: Any?): E = x as E

fun useA(): String {
    val x: Any = Logout("b")
    return asE<Logout>(x).user
}

fun useB(): String = asE<Logout>(Logout("c")).user

fun useC(): String = asNullable<Logout>(Logout("d")).user

fun useD(): String {
    val y: Any? = Logout("e")
    return asNullable<Logout>(y).user
}

fun main() {
    println(useA())
    println(useB())
    println(useC())
    println(useD())
}
