fun main() {
    println(setOf(*Array(2) { arrayOf("z") }).size)
    println(setOf(*Array(3) { "k" }).size)
    println(setOf(*Array(2) { arrayOf("z") }).first()[0])
}
