import java.util.HashMap

@JvmInline
value class Email(val raw: String) {
    val domain: String get() = raw.substringAfter('@')
}

fun listMap(xs: List<Email>): List<String> = xs.map { it.domain }
fun listForEach(xs: List<Email>) { xs.forEach { println(it.domain) } }
fun listFilter(xs: List<Email>): List<Email> = xs.filter { it.raw.length > 3 }
fun listAny(xs: List<Email>): Boolean = xs.any { it.domain == "a.org" }
fun listAll(xs: List<Email>): Boolean = xs.all { it.raw.isNotEmpty() }
fun listCount(xs: List<Email>): Int = xs.count { it.domain == "a.org" }
fun listFirst(xs: List<Email>): Email = xs.first { it.domain == "b.com" }
fun listLast(xs: List<Email>): Email = xs.last { it.domain == "b.com" }
fun listSumOf(xs: List<Email>): Int = xs.sumOf { it.raw.length }
fun listAssociateBy(xs: List<Email>): Map<String, Email> = xs.associateBy { it.domain }
fun listGroupBy(xs: List<Email>): Map<String, List<Email>> = xs.groupBy { it.domain }
fun listSortedBy(xs: List<Email>): List<Email> = xs.sortedBy { it.domain }
fun listMapNotNull(xs: List<Email>): List<String> = xs.mapNotNull { if (it.domain.isEmpty()) null else it.domain }
fun listJoin(xs: List<Email>): String = xs.joinToString(";") { it.domain }
fun listNullFirst(xs: List<Email?>): Email? = xs.first { it?.domain == "b.com" }
fun listNullLast(xs: List<Email?>): Email? = xs.last { it != null }

fun valuesMap(byId: HashMap<Int, Email>): List<String> = byId.values.map { it.domain }.sorted()
fun valuesForEach(byId: HashMap<Int, Email>) { byId.values.forEach { println(it.domain) } }
fun valuesFilter(byId: HashMap<Int, Email>): List<Email> = byId.values.filter { it.raw.length > 3 }
fun valuesFirst(byId: HashMap<Int, Email>) { println(byId.values.first { it.domain == "b.com" }) }
fun valuesSumOf(byId: HashMap<Int, Email>): Int = byId.values.sumOf { it.raw.length }
fun valuesAssociateBy(byId: HashMap<Int, Email>): Map<String, Email> = byId.values.associateBy { it.domain }
fun valuesGroupBy(byId: HashMap<Int, Email>): Map<String, List<Email>> = byId.values.groupBy { it.domain }
fun valuesSortedBy(byId: HashMap<Int, Email>): List<Email> = byId.values.sortedBy { it.domain }
fun valuesMapNotNull(byId: HashMap<Int, Email>): List<String> = byId.values.mapNotNull { if (it.domain.isEmpty()) null else it.domain }

fun main() {
    val xs = listOf(Email("x@a.org"), Email("yy@b.com"), Email("zzzz@c.net"))
    println(listMap(xs))
    listForEach(xs)
    println(listFilter(xs))
    println(listAny(xs))
    println(listAll(xs))
    println(listCount(xs))
    println(listFirst(xs))
    println(listLast(xs))
    println(listSumOf(xs))
    println(listAssociateBy(xs))
    println(listGroupBy(xs))
    println(listSortedBy(xs))
    println(listMapNotNull(xs))
    println(listJoin(xs))
    println(listNullFirst(listOf<Email?>(Email("x@a.org"), null, Email("yy@b.com"))))
    println(listNullLast(listOf<Email?>(Email("x@a.org"), null)))

    val byId = HashMap<Int, Email>()
    byId[1] = Email("x@a.org")
    byId[2] = Email("yy@b.com")
    byId[3] = Email("zzzz@c.net")
    println(valuesMap(byId))
    valuesForEach(byId)
    println(valuesFilter(byId).size)
    println(valuesFirst(byId))
    println(valuesSumOf(byId))
    println(valuesAssociateBy(byId).keys.sorted())
    println(valuesGroupBy(byId).keys.sorted())
    println(valuesSortedBy(byId).map { it.raw }.sorted())
    println(valuesMapNotNull(byId).sorted())
}
