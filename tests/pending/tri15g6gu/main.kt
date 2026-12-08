object Registry {
    val x by lazy { listOf("a", "").filterNot { it.isEmpty() } }
}

fun main() {
    println(Registry.x)
}
