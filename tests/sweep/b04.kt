// Set algebra over data classes: union, intersect, subtract, HashSet of data classes, sets of pairs.
data class Tag(val name: String, val level: Int)

data class Member(val id: Int, val team: String)

class Roster {
    private val members = LinkedHashSet<Member>()

    fun add(m: Member): Boolean = members.add(m)

    fun teams(): Set<String> = members.mapTo(sortedSetOf()) { it.team }

    fun inTeam(team: String): Set<Int> =
        members.filter { it.team == team }.mapTo(HashSet()) { it.id }

    fun size(): Int = members.size
}

fun tagSets(): Triple<Set<Tag>, Set<Tag>, Set<Tag>> {
    val a = setOf(Tag("kotlin", 2), Tag("jvm", 1), Tag("rust", 3))
    val b = setOf(Tag("jvm", 1), Tag("go", 2), Tag("rust", 3), Tag("rust", 4))
    val c = setOf(Tag("jvm", 1), Tag("kotlin", 2))
    return Triple(a, b, c)
}

fun main() {
    val (a, b, c) = tagSets()
    println("union=${(a union b).size}")
    println("intersect=${(a intersect b).map { it.name }.sorted()}")
    println("subtract=${(a subtract b).map { it.name }.sorted()}")
    println("c subset of a: ${a.containsAll(c)}")
    println("same level keys: ${a.map { it.level }.toSet()}")
    val byName = (a + b).groupBy { it.name }.mapValues { (_, v) -> v.size }
    println(byName.toSortedMap())

    val roster = Roster()
    val added = listOf(
        Member(1, "core"),
        Member(2, "ui"),
        Member(1, "core"),
        Member(3, "core"),
        Member(4, "infra")
    ).map { roster.add(it) }
    println("added=$added size=${roster.size()}")
    println("teams=${roster.teams()}")
    println("core=${roster.inTeam("core").sorted()}")

    val pairs = mutableSetOf<Pair<Int, Int>>()
    for (x in 1..4) for (y in x..4) if ((x + y) % 3 != 0) pairs += x to y
    println("pairs=${pairs.size} has(2,4)=${(2 to 4) in pairs}")
    val diag = pairs.filter { it.first == it.second }
    println("diag=$diag")

    val hs = HashSet<Tag>()
    hs.add(Tag("x", 1))
    hs.add(Tag("x", 1).copy())
    hs.add(Tag("x", 2))
    println("hs=${hs.size} contains=${hs.contains(Tag("x", 2))}")

    val evens = (1..20).filter { it % 2 == 0 }.toSet()
    val squares = setOf(1, 4, 9, 16, 25)
    println("evens∩squares=${evens intersect squares}")
    println("squares-evens=${squares - evens}")
    val sym = (evens - squares) union (squares - evens)
    println("symmetric size=${sym.size} sorted=${sym.sorted().take(5)}")

    val mapOfSets = mapOf("a" to setOf(1, 2), "b" to setOf(2, 3), "c" to setOf(3, 4))
    val common = mapOfSets.values.reduce { acc, s -> acc intersect s }
    println("common=$common")
    val anyUnion = mapOfSets.values.fold(emptySet<Int>()) { acc, s -> acc + s }
    println("all=${anyUnion.sorted()}")
    println(Tag("z", 0) in setOf(Tag("z", 0)))
    println(setOf(Member(1, "a")) == setOf(Member(1, "a")))
}
