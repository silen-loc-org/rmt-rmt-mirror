// `as E` of a reified type argument over a known null (row 15u37i4a): the null check of a known null is folded to its
// throw. Runs: the NullPointerException is caught, and a non-null operand still reads its field.
class Logout(val user: String)

inline fun <reified E : Any> asNullable(x: Any?): E = x as E

fun useNull(): String {
    val y: Any? = null
    return try {
        asNullable<Logout>(y).user
    } catch (e: NullPointerException) {
        "npe"
    }
}

fun useSome(): String {
    val y: Any? = Logout("kept")
    return asNullable<Logout>(y).user
}

fun main() {
    println(useNull())
    println(useSome())
}
