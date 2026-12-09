fun f(): Char = 'a'
fun main() {
    for (c in (f()..'e').reversed()) print(c)
    println()
}
