fun main() {
    println(setOf(*Array(2) { arrayOf("z") }).size)
    println(setOf(*Array(2) { "z" }).size)
}
