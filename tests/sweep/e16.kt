// A generic repository with variance: a producer interface (out T), a consumer interface (in T), a
// generic class bounded by an Entity interface, a Map index built with getOrPut, and extension functions.
interface Entity {
    val key: String
}

interface Source<out T> {
    fun all(): List<T>
    fun first(): T? = all().firstOrNull()
}

interface Sink<in T> {
    fun accept(item: T): Boolean
}

data class User(override val key: String, val age: Int) : Entity
data class Team(override val key: String, val members: List<String>) : Entity

class Repo<T : Entity>(initial: Collection<T> = emptyList()) : Source<T>, Sink<T> {
    private val items = LinkedHashMap<String, T>()
    private val byAge = HashMap<Int, MutableList<String>>()

    init {
        initial.forEach { accept(it) }
    }

    override fun accept(item: T): Boolean {
        if (items.containsKey(item.key)) return false
        items[item.key] = item
        val tag = (item as? User)?.age ?: -1
        byAge.getOrPut(tag) { mutableListOf() }.add(item.key)
        return true
    }

    override fun all(): List<T> = items.values.toList()

    fun get(key: String): T? = items[key]

    fun indexFor(age: Int): List<String> = byAge[age].orEmpty()

    fun <R> project(f: (T) -> R): List<R> = items.values.map(f)
}

fun countAll(src: Source<Entity>): Int = src.all().size

fun feed(sink: Sink<User>, users: List<User>): Int = users.count { sink.accept(it) }

fun <T : Entity> Source<T>.keys(): List<String> = all().map { it.key }

fun describeFirst(src: Source<*>): String = "first=${src.first()}"

fun main() {
    val users = Repo<User>(listOf(User("ann", 31), User("bob", 27), User("cy", 31)))
    val teams = Repo<Team>()
    println(teams.accept(Team("core", listOf("ann", "bob"))))
    println(teams.accept(Team("core", listOf("x"))))
    println(users.all())
    println(users.get("bob")?.age)
    println(users.get("zed"))
    println(users.indexFor(31))
    println(users.indexFor(99))
    println(users.project { it.age * 2 })
    println(users.keys())
    println(teams.keys())
    println(countAll(users))
    println(countAll(teams))
    val mixed: Source<Entity> = users
    println(mixed.first())
    println(describeFirst(teams))
    val extra = Repo<User>()
    println(feed(extra, users.all() + User("dee", 40)))
    println(extra.all().map { it.key })
    val sink: Sink<User> = extra
    println(sink.accept(User("ann", 1)))
    println(extra.indexFor(40))
    println(extra.first())
}
