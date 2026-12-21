// `as E` of a reified type argument over a new object or a local copy of one (row 15u37i4): the null check of a
// new object is decided and goes; a null operand still throws the NullPointerException.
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

fun useNull(): String {
    val y: Any? = null
    return try {
        asNullable<Logout>(y).user
    } catch (e: NullPointerException) {
        "npe"
    }
}

fun main() {
    println(useA())
    println(useB())
    println(useC())
    println(useD())
    println(useNull())
}
