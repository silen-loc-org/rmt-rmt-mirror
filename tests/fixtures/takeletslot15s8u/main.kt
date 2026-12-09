class Store {
    fun t2(name: String?): Int? {
        return name?.takeIf(String::isNotBlank)?.length
    }

    fun t3(name: String?): Int? {
        return name?.takeIf { it.isNotBlank() }?.length
    }
}

fun main() {
    val s = Store()
    println(s.t2("b"))
    println(s.t3("b"))
}
