// Generic extensions on companions and a repository with a companion factory and bounded type parameters.
interface Entity {
    val id: Long
}

data class User(override val id: Long, val name: String) : Entity
data class Order(override val id: Long, val user: Long, val cents: Int) : Entity

class Repo<T : Entity> private constructor(private val items: MutableMap<Long, T>) {
    fun save(item: T): T {
        items[item.id] = item
        return item
    }

    fun find(id: Long): T? = items[id]

    fun all(): List<T> = items.values.sortedBy { it.id }

    fun <R> project(f: (T) -> R): List<R> = all().map(f)

    companion object {
        fun <T : Entity> empty(): Repo<T> = Repo(LinkedHashMap())

        fun <T : Entity> of(vararg items: T): Repo<T> {
            val repo = empty<T>()
            items.forEach { repo.save(it) }
            return repo
        }
    }
}

class Registry private constructor() {
    private val names = sortedSetOf<String>()

    fun register(name: String) {
        names += name
    }

    fun names(): Set<String> = names

    companion object {
        val shared: Registry by lazy { Registry().also { it.register("boot") } }
        const val LIMIT = 3
    }
}

fun Registry.Companion.limitText(): String = "limit=${Registry.LIMIT}"

fun <T> List<T>.second(): T? = if (size >= 2) this[1] else null

fun <T> maxBy2(a: T, b: T, order: Comparator<in T>): T where T : Any =
    if (order.compare(a, b) >= 0) a else b

fun totalCents(orders: List<Order>): Int = orders.sumOf { it.cents }

fun main() {
    val users = Repo.of(User(2, "bo"), User(1, "al"), User(3, "cy"))
    val orders = Repo.of(Order(10, 1, 500), Order(11, 3, 250), Order(12, 1, 75))
    println(users.all().map { it.name })
    println(users.find(2)?.name)
    println(users.find(9))

    val byUser = orders.all().groupBy { it.user }
    for ((uid, list) in byUser.toSortedMap()) {
        val who = users.find(uid)?.name ?: "?"
        println("$who: ${totalCents(list)} in ${list.size} orders")
    }
    println(orders.project { it.cents / 25 })
    println(orders.project { "o${it.id}" }.joinToString())

    val empty: Repo<User> = Repo.empty()
    println(empty.all().isEmpty())

    Registry.shared.register("alpha")
    Registry.shared.register("alpha")
    Registry.shared.register("beta")
    println(Registry.shared.names())
    println(Registry.limitText())
    println(Registry.LIMIT * 2)

    println(listOf(4, 8, 15).second())
    println(emptyList<String>().second())
    println(maxBy2("pear", "fig", compareBy { it.length }))
    println(maxBy2(3, 9, Comparator.reverseOrder()))

    val repoWithCount = Repo.of(*Array(4) { User(it.toLong() + 100, "u$it") })
    println(repoWithCount.all().map { it.id })
    val lookup = users.find(3)!!
    println(lookup.copy(name = lookup.name.uppercase()))
    println(lookup == User(3, "cy"))
}
