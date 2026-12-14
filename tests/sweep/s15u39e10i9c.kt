// getOrThrow and getOrDefault of a Result over a value class of the module, in lambdas and directly.
@JvmInline
value class Email(val raw: String)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun main() {
    val emails = listOf("a@1", "b", "c@3").map { validateEmail(it) }
    println(emails.filter { it.isSuccess }.map { it.getOrThrow().raw })
    println(emails.filter { it.isSuccess }.map { it.getOrDefault(Email("z")).raw })
    val x = validateEmail("e@y").getOrThrow()
    println(x)
    println(x.raw)
    println(validateEmail("bad").getOrDefault(Email("d")))
    println(validateEmail("e@y").recover { Email("f") }.getOrThrow().raw)
    println(validateEmail("e@y").getOrDefault(Email("d")))
}
