class Store {
    val items = mutableSetOf<String>()

    fun drop(s: String) {
        items.remove(s)
    }

    fun t1(uri: String, name: String) {
        name.takeIf { it.isNotBlank() }?.let { drop(uri + it) }
    }

    fun t2(name: String?): Int? {
        return name?.takeIf(String::isNotBlank)?.length
    }

    fun t3(name: String?): Int? {
        return name?.takeIf { it.isNotBlank() }?.length
    }
}

fun main() {
    val s = Store()
    s.t1("a", "b")
    println(s.t2("b"))
    println(s.t3("b"))
    println(s.items)
}
