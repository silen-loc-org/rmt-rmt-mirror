// kotlin.Result.getOrNull over a nullable value class of the module: the erased value is cast to the class and
// unboxed null-safely, then boxed again for a `val`.
@JvmInline
value class Email(val raw: String)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun main() {
    val x = validateEmail("e@y").getOrNull()
    println(x)
    println(x?.raw)
    println(validateEmail("e@y").getOrNull())
    println(x == null)
    val list = listOf(validateEmail("a@1"), validateEmail("b"))
    println(list.map { it.getOrNull()?.raw })
}
