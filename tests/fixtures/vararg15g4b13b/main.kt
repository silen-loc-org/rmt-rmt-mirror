fun f(s: String): List<String> = s.split(',', ';')
fun g(s: String): List<String> = s.split(';')
fun main() {
    println(f("a,b;c"))
    println(g("x;y"))
}
