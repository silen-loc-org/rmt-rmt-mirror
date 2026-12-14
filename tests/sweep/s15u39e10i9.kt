// Inline and erased library calls over value classes of the module: zip (with and without transform),
// mutableListOf of a nullable value class, mapCatching, recover, all.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Email(val raw: String)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun pairs(skus: List<Sku>, qtys: List<Qty>): List<Pair<Sku, Qty>> = skus.zip(qtys)

fun buildOrder(id: Int, mail: String): Result<String> =
    validateEmail(mail).mapCatching { e -> "$id:${e.raw}" }

fun main() {
    val skus = listOf(Sku("a"), Sku("b"), Sku("c"))
    val qtys = listOf(Qty(1), Qty(2))
    println(skus.zip(qtys))
    println(pairs(skus, qtys))
    println(skus.zip(qtys) { s, q -> "${s.code}:${q.units}" })
    println(qtys.zip(skus) { q, s -> s to q.units })
    println(skus.zip(listOf(3, 4)).map { it.first.code })

    val sizes: MutableList<Qty?> = mutableListOf()
    sizes.add(Qty(1))
    sizes.add(null)
    println(sizes)
    val names = mutableListOf<Sku?>()
    names.add(Sku("z"))
    println(names.size)

    println(buildOrder(1, "ada@x"))
    println(buildOrder(2, "nobody"))

    println(validateEmail("broken").recover { Email("fallback") })
    val emails = listOf("a@1", "b", "c@3").map { validateEmail(it) }
    println(emails.all { it.isSuccess })
    println(emails.filter { it.isSuccess }.map { it.recover { Email("x") }.isSuccess })
}
