// kotlin.Result.getOrThrow and getOrDefault over a value class of the module over a reference: the erased value is
// cast to the class and unboxed (`checkcast Email; unbox-impl`).
@JvmInline
value class Email(val raw: String)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun main() {
    val x = validateEmail("e@y").getOrThrow()
    println(x)
    println(x.raw)
    val d = validateEmail("bad").getOrDefault(Email("d"))
    println(d)
}
