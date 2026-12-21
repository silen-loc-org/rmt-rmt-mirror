// `as E` of a reified type argument over a known null (row 15u37i4a): kotlinc folds the null check of a known null
// to its throw, with no `dup; ifnonnull` and no dead `getUser` call.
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

fun main() {
    println(useNull())
}
