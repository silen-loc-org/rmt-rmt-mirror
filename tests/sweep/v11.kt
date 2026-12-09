fun main() { val primes = (2..50).filter { n -> (2 until n).none { n % it == 0 } }; println(primes) }
