# Algorithms and correctness

## Exact arithmetic and rational graphs

The Rust `Z` type wraps Malachite's `Integer`. Integer division rounds toward zero. Modular filtering uses the nonnegative residue for a positive modulus. `Q` uses a positive denominator and divides out the numerator-denominator gcd. Polynomials store coefficients in ascending order. The code uses Horner evaluation, monic linear factors, monic long division, and Newton divided differences. It checks a supplied affine conjugacy by evaluating at enough points to force the polynomial identity.

Write $f(x)=D^{-1}\sum_{i=0}^d a_i x^i$ with $D>0$ and a primitive integer tuple $(D,a_0,\ldots,a_d)$. For a prime $p$ and $v_p(x)=-k<0$, if $p\nmid a_d$, the leading term is the unique term of smallest valuation and the denominator grows under iteration. More generally, the same happens when both inequalities hold.

$$
(d-i)k>v_p(a_d)-v_p(a_i)\quad(0\le i<d,\ a_i\ne0),
\qquad (d-1)k>v_p(a_d)-v_p(D).
$$

They imply $v_p(f(x))<-k$ and persist for larger $k$. This proves the prime-by-prime denominator refinement. The original grid modulus is $|a_d|$. The search engine optionally factors $|a_d|\le10^{12}$ by trial division to sharpen it. The manuscript verifier uses the original grid and the printed radii.

For a supplied radius $R$, put $x=s(R+z)$ for $s=\pm1$ and expand $\operatorname{sgn}(a_d s^d)f(s(R+z))-c(R+z)$. A positive constant and nonnegative higher coefficients certify $|f(x)|>c|x|$ for $z\ge0$. This handles the quadratic at $R=8,c=17/16$. The automatic radius doubles from 2 until an absolute leading-term bound gives $|f(x)|\ge2|x|$ at the boundary. Dividing the inequality by $|x|^d$ extends it to both rays.

For a certified radius and denominator modulus $q$, take $x=k/q$ with $-qR<k<qR$. Integer Horner evaluates the image numerator against denominator $Dq^{d-1}$ in grid coordinates. Retain an arrow when the image is a grid index. The computation uses arbitrary-precision integers unless the absolute homogeneous Horner bound at $qR$ certifies that all intermediate values fit `i128`. Following paths retains exactly the nodes eventually reaching a cycle in this finite graph. Infinity contributes one point. A grid cap can leave a candidate's exact count undetermined. The opt-in invariant-set path checks exact closure on a supplied rational set and adds infinity to obtain a lower bound.

## Fibre searches and degree raising

Equal power sums through degree $d-1$ give equal nonconstant coefficients by Newton identities. PTE verification checks both descriptions and disjointness. For every pair the search proposes all $2d(2d-1)$ ordered targets, including two targets in the same fibre. Reversing the roots as well just exchanges target roles. Lifts use both orientations since the zero and nonzero levels play different roles. Passing `--top` ranks the exact graphs by count, then by proposal order.

For a quartic, the roots $\{\pm a,\pm b\}$ give $x^4-(a^2+b^2)x^2+a^2b^2$. For a sextic, the roots are $\{\pm a,\pm b,\pm(a+b)\}$. Its root polynomial has coefficients $1,-2N,N^2$ at powers 6, 4, 2, where $N=a^2+ab+b^2$. Equality of norms gives common nonconstant coefficients. Quadratic levels come from squares of radii, and the general generator groups by the full moment signature. Disjoint split sets have distinct levels. Any output-affine map is determined by the images of two levels. The code checks that every other image lands in the selected union, making the union forward invariant regardless of its cycle and tail structure.

For a partial level, dividing $P_A$ by $P_B$ gives a constant remainder $K$ if all points of $B$ have that common image. The quotient may be any rational polynomial. With a root core and no prescribed second level, the program groups bounded rational points by their exact $P_A$-values. An offset $b$ and an arrow $x\mapsto y$ set the scale to $(y-b)/P_A(x)$. In addition to arrows into the sampled targets, it tests $x\mapsto x$ and $x\mapsto -x$ to find periodic components. It runs the exact graph when the sample already meets the requested threshold. The sample is a lower bound and can miss polynomials whose additional points lie beyond it. The odd symmetric defaults include the root zero and use the offset zero.

For a lift, $P_A(a)=0$ implies $F_t(a)=a$, each point of the $K$-level maps to $t$, and $t$ is fixed. When $a,u,t$ satisfy the distinctness and denominator conditions, the parameter formula gives $F_t(u)=a$. The verifier checks the arrows and, in the ideal case, verifies $F_t-t=(t-x)P_B/K$. The proposal stream is deduplicated by exact $t$. It includes independent small $t$ values and tests each surviving map with the exact graph routine, subject to its cap. To pass fibres between modes, use the recovered points as `lift --a ... --b ...`.

## Moment search and matching

For distinct nodes $x_i$, take $w_i=\prod_{j\ne i}(x_i-x_j)^{-1}$. For the interpolant $f$, $M_j=\sum_i w_i x_i^j f(x_i)$ is the top coefficient of the remainder of $x^j f$ modulo the node polynomial. If previous moments vanish, this extracts the next coefficient of $f$ in descending order. Exact degree $d$ on $n$ nodes is equivalent to $n-d-1$ vanishing moments followed by a nonzero moment. The verifier also constructs the Newton interpolant and checks the arrows by Horner evaluation.

Each moment row over possible arrows is independently cleared of denominators and made primitive. The array stores contributions modulo 4294967291. For each split of the available targets between left and right sources, enumerate both half assignments and match the full vector of complementary sums. The number of active key coordinates follows the number of required vanishing moments. Fixed arrows contribute an offset. The table retains every assignment sharing a key. Each full assignment must pass the graph condition and exact interpolation checks. A valid exact solution survives an untruncated modular join.

The signed engine uses $y_i=f(a_i)/a_i$ at $a_i^2$, interpolating $g$ in $f(x)=xg(x^2)$. One unsigned cycle on magnitudes and negative total sign product yield a $2m$-cycle through the two signs of every magnitude. The search tests this by traversing the lifted graph. A magnitude self-loop is excluded because these searches use multiple magnitudes. Ordered certificates are stored separately from the points used by the search. General cycles can start at the least node. For a tail, remove the endpoint from free sources and the start from available images. The endpoint is fixed and receives exactly one other arrow. A full traversal must reach it.

The tail search tests a necessary residue condition. If a grid is $p$-integral and gives at least $d+1$ distinct residues, a unit Vandermonde determinant gives $p$-integral interpolant coefficients. If two positions have the same residue, their successor residues agree. Any repeated residue sequence must continue periodically to the constant residue at the endpoint, forcing every residue from the first occurrence to the endpoint to be equal. Thus a repeated residue class is a terminal suffix, and different primes' suffix sets are nested. The engine tests these conditions and restricts endpoints on a full join. The seeded local path generator also puts the suffix at the end. Local reassignment tests only a subset of all paths.

Integer point-set generation fixes the minimum at zero, removes common scale, and keeps the lexicographically smaller reflection. These reductions follow by affine conjugacy. Bounded rational generation removes duplicate reduced coordinates and allows some affine-equivalent grids. Odd search magnitudes are positive.

## Interval lattice

For $0\le x<N$, the vectors $(\binom{x}{j})_{x=0}^{N-1}$ for $0\le j\le d$ span all integral value vectors of degree at most $d$, by finite differences at zero. Exact LLL with $\delta=99/100$ reduces the basis. A bounded sparse scan combines the nonconstant vectors, and the $d$-th difference detects exact degree. If the range width is below $N$, translate the images into $[0,N-1]$, interpolate, and verify every integer image. The program tests exact graphs for all compatible translated and reflected outputs within its grid cap. The invariant interval itself certifies a lower bound. Sparse enumeration in an LLL basis can miss a short lattice vector.

## Elementary interpolation fallback

The binomial polynomial `b(x) = x(x-1)⋯(x-d+1)/d!` vanishes at `0,…,d-1` and is one at `d`. The maps `x+1-(d+1)b(x)` and `x+1-b(x)` give a cycle of length `d+1` or a tail of length `d` to a fixed point, respectively. The engine constructs the rational coefficients from the formula and the coordinator verifies the resulting orbit.

## Search scope

A sufficiently wide join on one fixed grid is exhaustive for image assignments when it finishes without a hit and before the work cap. In the presence of a hit the worker stops at a witness. Local reassignment, bounded node families, sampled normalisations, bounded root subsets and sparse lattice searches have narrower scopes. The independent release checker uses explicit Lagrange interpolation and exact rational arrow checks, plus a separate unrefined exact graph enumeration for complete counts. [Work limits and checkpoint behaviour](unified-search.md)
