class Box(val size: Int, val label: String?)

class Counter(var count: Int)

class User(val name: String)

fun firsts(): (Pair<String, Int>) -> String = Pair<String, Int>::first

fun sizes(): (Box) -> Int = Box::size

fun labels(): (Box) -> String? = Box::label

fun counts(): (Counter) -> Int = Counter::count

fun names(users: List<User>): List<String> = users.map(User::name).filter { it.isNotEmpty() }

fun main() {
    println(firsts()(Pair("a", 1)))
    println(sizes()(Box(3, "x")))
    println(labels()(Box(3, null)))
    println(counts()(Counter(2)))
    val f = User::name
    println(f(User("a")))
    println(names(listOf(User("b"))))
    val g = Counter::count
    println(g(Counter(4)))
}
