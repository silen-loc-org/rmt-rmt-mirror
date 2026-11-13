typealias Count = Int
typealias Name = String

fun same(c: Count): Count = c

fun label(n: Name, c: Count) {
    println(n)
    println(c)
}

fun main() {
    label("bo", same(3))
}
