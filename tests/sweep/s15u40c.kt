// Overrides of generic members that take or return value classes: the bridges unbox and box, through
// objects, abstract classes, interfaces and generic calls.
interface Repo<T> {
    fun put(item: T): String
    fun first(): T
}

@JvmInline
value class Id(val v: Long)

@JvmInline
value class Name(val s: String)

class IdRepo : Repo<Id> {
    private val items = ArrayList<Long>()
    override fun put(item: Id): String {
        items.add(item.v)
        return "put:" + item.v
    }
    override fun first(): Id = if (items.isEmpty()) Id(-1L) else Id(items[0])
}

abstract class Mapper<A, B> {
    abstract fun map(a: A, b: A): B
}

class NameMapper : Mapper<Name, Name>() {
    override fun map(a: Name, b: Name): Name = Name(a.s + "+" + b.s)
}

interface Source<T> {
    fun next(): T
}

fun interface Maker<T> {
    fun make(seed: Int): T
}

fun <T> run(r: Repo<T>, items: List<T>): List<String> = items.map { r.put(it) }

fun main() {
    val repo: Repo<Id> = IdRepo()
    println(repo.put(Id(7L)))
    println(repo.first().v)
    println(run(repo, listOf(Id(1L), Id(2L))))
    val anon = object : Repo<Name> {
        private var last = Name("none")
        override fun put(item: Name): String {
            last = item
            return "anon:" + item.s
        }
        override fun first(): Name = last
    }
    println(anon.put(Name("x")))
    println(anon.first().s)
    println(NameMapper().map(Name("a"), Name("b")).s)
    val src = object : Source<Id> {
        var n = 0L
        override fun next(): Id = Id(++n)
    }
    println(src.next().v + src.next().v)
    val maker = Maker<Name> { seed -> Name("m$seed") }
    println(maker.make(4).s)
    val nums: Repo<Id> = IdRepo()
    println(nums.put(Id(3L)) + nums.first().v)
}
