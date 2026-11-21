@Deprecated("Use Sha256.hash", ReplaceWith("Sha256.hash(payload)", "org.http4k.security.Sha256"))
fun hashIt(payload: String): String = payload

@Deprecated(
    message = "first " +
        "second",
    replaceWith = ReplaceWith("fresh()", "a.b.C", "d.e.F")
)
fun joined(): Int = 4

fun fresh(): Int = 3

fun main() {
    println(hashIt("x"))
    println(joined())
}
